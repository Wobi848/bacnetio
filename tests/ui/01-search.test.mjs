import { assert, focusOn, open, openFold } from "./helpers.mjs";

// The overview's next step searches; devices fill in with names, the sidebar counts them.
export default {
  name: "Search: devices with names, count, notes",
  async run({ page, base }) {
    await open(page, base);
    assert.equal(await page.textContent("#next"), "Find devices");
    // the empty device list offers the same next step in its own place, and it starts the search
    await page.click(".tabs a[data-area=workspace]");
    assert.equal(await page.textContent("#devices-list .empty [data-act=find]"), "Find devices");
    assert.equal(await page.textContent("#next"), "Find devices", "the button at the top right stays");
    await page.click("#devices-list .empty [data-act=find]");
    await page.waitForFunction(() => document.querySelectorAll(".row[data-device]").length === 2 && !document.querySelector(".progress"), null, { timeout: 30000 });
    const names = await page.$$eval(".row[data-device] .name", (cells) => cells.map((cell) => cell.textContent));
    assert.deepEqual(names.sort(), ["AHU-01", "DDC_#21"]);
    assert.equal(await page.textContent(".tabs a[data-area=workspace] .n"), "2");
    // the area you are on is marked by a bar and a light ground, not filled like the next step
    const ground = (selector) => page.locator(selector).evaluate((element) => getComputedStyle(element).backgroundColor);
    assert.notEqual(await ground(".tabs a[aria-current=page]"), await ground("#next"));
    assert.match(await page.textContent(".pagehead p"), /2 devices in 127\.0\.0\.0\/29/);
    // a note on what bacnetio already worked around informs, it does not warn; one to act on stays orange
    const strips = await page.$$eval(".strips .strip", (all) => all.map((strip) => [strip.className, strip.textContent]));
    for (const [kind, text] of strips) {
      if (/works around it|asks every address|answered only when asked directly/.test(text)) assert.match(kind, /\binfo\b/, text);
      if (/port is in use/.test(text)) assert.doesNotMatch(kind, /\binfo\b/, text);
    }
    // a note is one line: what happened and what to do; the technical text is behind Details
    const port = page.locator(".strip.note:has-text('port is in use')");
    assert.match(await port.locator(".note-line").textContent(), /in use by another program.*Close the other BACnet program and search again\.$/);
    assert.equal(await port.locator(".note-technical").count(), 0);
    assert.equal(await page.locator(".strips").getByText("so another port was used").count(), 0);
    await port.locator("[data-act=note-details]").click();
    assert.match(await port.locator(".note-technical").textContent(), /^The BACnet port is in use \(.+\), so another port was used/);
    // Hide moves every note into the status bar, with their number, from where they open again
    const count = await page.locator(".strip.note").count();
    // by keyboard, the focus stays on a control that is still there: Details, then the status bar's button, then Hide
    await focusOn(page, port.locator("[data-act=note-details]"));
    await page.keyboard.press("Enter");
    assert.equal(await page.locator(".note-technical").count(), 0);
    assert.equal(await page.evaluate(() => document.activeElement.dataset.act), "note-details");
    await page.keyboard.press("Enter");
    assert.equal(await page.locator(".note-technical").count(), 1);
    await focusOn(page, port.locator("[data-act=hide-notes]"));
    await page.keyboard.press("Enter");
    assert.equal(await page.locator(".strip.note").count(), 0);
    assert.equal(await page.evaluate(() => document.activeElement.dataset.act), "show-notes");
    assert.equal(await page.textContent("#status .notes-chip"), count === 1 ? "1 note" : `${count} notes`);
    await page.keyboard.press("Enter");
    assert.equal(await page.locator(".strip.note").count(), count);
    assert.equal(await page.evaluate(() => document.activeElement.dataset.act), "hide-notes");
    // the technical text opened before is still open: the note is named by what it says, not by its place
    assert.equal(await page.locator(".note-technical").count(), 1);
    assert.equal(await page.locator("#status .notes-chip").count(), 0);
    // a new search shows hidden notes again
    await page.locator("[data-act=hide-notes]").first().click();
    await page.click("#search-settings");
    await page.click(".search-settings [data-act=find]");
    await page.waitForFunction((n) => document.querySelectorAll(".strip.note").length === n && !document.querySelector(".progress"), count, { timeout: 30000 });
    assert.equal(await page.locator("#status .notes-chip").count(), 0);
    // the name is the data: shown whole in a narrow list, where the vendor gives way
    await page.setViewportSize({ width: 1366, height: 768 });
    const cut = await page.$$eval(".row[data-device] .name", (cells) => cells.filter((cell) => cell.scrollWidth > cell.clientWidth).length);
    assert.equal(cut, 0);
    // the search finds the devices and stops: each list is read when its device is opened
    const objects = () => page.$$eval(".row[data-device] .objects", (cells) => cells.map((cell) => cell.textContent));
    assert.ok((await objects()).every((text) => /: not read$/.test(text)), `object counts: ${await objects()}`);
    // switched on, the search also knows each device's objects, without anyone opening a device
    await page.click("#search-settings");
    await openFold(page, "slow");
    await page.check("#object-lists");
    await page.click(".search-settings [data-act=find]");
    await page.waitForFunction(() => document.querySelectorAll(".row[data-device]").length === 2 && !document.querySelector(".progress") && [...document.querySelectorAll(".row[data-device] .objects")].every((cell) => /\d$/.test(cell.textContent)), null, { timeout: 30000 });
    assert.ok((await objects()).every((text) => /: [1-9]\d*$/.test(text)), `object counts: ${await objects()}`);
  },
};
