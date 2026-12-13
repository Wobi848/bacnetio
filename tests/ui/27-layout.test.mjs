import { assert, load, open, openDevice, searchInUi } from "./helpers.mjs";

// In every language, width and theme: nothing runs out of the window, no button, field or state
// chip is cut off, the page never scrolls sideways. With a controller of 170+ points and long names.

const AREAS = ["workspace", "problems", "watch", "recording", "log", "settings", "sites"];
const WIDTHS = [390, 1000, 1250, 1600];
const LANGUAGES = ["en", "de", "fr", "it", "es"];
const THEMES = ["light", "dark"];

const problems = (page) =>
  page.evaluate(() => {
    const box = (element) => element.getBoundingClientRect();
    const shown = (element) => box(element).width > 0 && box(element).height > 0 && getComputedStyle(element).visibility !== "hidden";
    const out = [];
    for (const element of document.querySelectorAll("button, a.quiet, a.button, select, input")) {
      if (!shown(element) || element.closest(".tabs, .seg, .menu, .detail:not(.open), .rows")) continue;
      if (box(element).right > innerWidth + 1 || box(element).left < -1) out.push(`outside: ${(element.textContent || element.id).trim().slice(0, 30)}`);
    }
    for (const element of document.querySelectorAll(".toolbar button, .toolbar a.quiet, #next, .card button, .setting button, .detail button, .side-card button, .side-card .state, .side-foot a, .areas-button, .areas-button .cut, .row.devices:not(.head) .objects, .pagehead h1")) {
      if (shown(element) && element.scrollWidth > element.clientWidth + 1) out.push(`cut off: ${element.textContent.trim().slice(0, 30)}`);
    }
    // a chip is a state: it must be readable whole, not cut off by its row or column
    for (const chip of document.querySelectorAll("#work .chip, .status .chip")) {
      if (!shown(chip)) continue;
      if (chip.scrollWidth > chip.clientWidth + 1) out.push(`chip cut off: ${chip.textContent.trim().slice(0, 30)}`);
      for (let up = chip.parentElement; up && up !== document.body; up = up.parentElement) {
        if (getComputedStyle(up).overflowX !== "visible" && box(chip).right > box(up).right + 1) {
          out.push(`chip cut off: ${chip.textContent.trim().slice(0, 30)}`);
          break;
        }
      }
    }
    // a group head sticks above its rows; it must not lie on the first of them
    for (const group of document.querySelectorAll(".rows .row.group")) {
      const next = group.nextElementSibling;
      if (shown(group) && next && shown(next) && box(next).top < box(group).bottom - 1) out.push(`group covers a row: ${group.textContent.trim().slice(0, 30)}`);
    }
    if (document.documentElement.scrollWidth > innerWidth) {
      const wide = [...document.querySelectorAll("body *")].filter((element) => shown(element) && box(element).right > innerWidth + 1 && !element.closest(".tabs"));
      out.push(`page too wide (${document.documentElement.scrollWidth} px): ${wide.slice(0, 3).map((element) => element.id || element.className || element.tagName).join(", ")}`);
    }
    return out;
  });

export default {
  name: "Layout (languages, widths, themes, areas, 170+ points, long names)",
  async run({ page, base }) {
    await open(page, base);
    const found = [];
    // before the first search: the sidebar says "Ready to search", the device list is empty
    for (const language of LANGUAGES) {
      await page.evaluate((lang) => localStorage.setItem("bacnetio.language", lang), language);
      for (const width of WIDTHS) {
        await page.setViewportSize({ width, height: 800 });
        for (const area of ["workspace", "problems", "watch"]) {
          // one full load, as below: a goto with a new hash and a reload made WebKit fail now and then
          await load(page, `${base}/?${language}-${width}#/${area}`);
          await page.waitForSelector(".side-card", { state: "attached" });
          for (const problem of await problems(page)) found.push(`not searched, ${language}, ${width} px, ${area}: ${problem}`);
        }
      }
    }
    await page.evaluate(() => localStorage.setItem("bacnetio.language", "en"));
    await page.setViewportSize({ width: 1500, height: 900 });
    await load(page, `${base}/?searched#/workspace`);
    await page.waitForSelector(".side-card", { state: "attached" });
    await searchInUi(page);
    // the device list as the search leaves it, with the object lists not read, in every language
    for (const language of LANGUAGES) {
      await page.evaluate((lang) => localStorage.setItem("bacnetio.language", lang), language);
      for (const width of [1366, 1920]) {
        await page.setViewportSize({ width, height: 800 });
        await load(page, `${base}/?list-${language}-${width}#/workspace`);
        await page.waitForSelector(".row[data-device]");
        for (const problem of await problems(page)) found.push(`device list, ${language}, ${width} px: ${problem}`);
      }
    }
    await page.evaluate(() => localStorage.setItem("bacnetio.language", "en"));
    await page.setViewportSize({ width: 1500, height: 900 });
    await openDevice(page, "DDC4000_#21");
    await page.click(".row[data-point]:has-text('Zuluft_Temperatur')");
    await page.waitForSelector(".detail .big");
    await page.click(".detail button[data-act=rec-add]");
    await page.click(".detail button[data-act=watch-add]");
    await page.click(".row.group:has-text('RA_Zone.07')");
    for (const language of LANGUAGES) {
      for (const theme of THEMES) {
        await page.evaluate(([lang, look]) => {
          localStorage.setItem("bacnetio.language", lang);
          localStorage.setItem("bacnetio.theme", look);
        }, [language, theme]);
        for (const width of WIDTHS) {
          await page.setViewportSize({ width, height: 800 });
          for (const area of AREAS) {
            // a query of its own makes this one full load; a changed hash alone would not reload
            await load(page, `${base}/?${language}-${theme}-${width}#/${area}`);
            await page.waitForSelector(".side-card", { state: "attached" });
            await page.waitForTimeout(area === "points" ? 600 : 200);
            // on a phone the list of areas, with Settings and Help in words, opens from the button
            if (width === 390) await page.click(".areas-button");
            for (const problem of await problems(page)) found.push(`${language}, ${theme}, ${width} px, ${area}: ${problem}`);
          }
        }
      }
    }
    // the laptop screen: the first point high up and the list wide with the details open
    await page.evaluate(() => {
      localStorage.setItem("bacnetio.language", "en");
      localStorage.setItem("bacnetio.theme", "light");
    });
    await page.setViewportSize({ width: 1366, height: 768 });
    await load(page, `${base}/?laptop#/workspace`);
    await page.waitForSelector(".row[data-point]");
    await page.click(".row[data-point]:has-text('Zuluft_Temperatur')");
    await page.waitForSelector(".detail .big");
    const first = await page.locator(".row[data-point]").first().boundingBox();
    if (first.y > 180) found.push(`1366 px: the first point at ${first.y} px`);
    const list = await page.locator(".listwrap").boundingBox();
    if (list.width < 760) found.push(`1366 px: the list ${list.width} px wide with the details open`);
    const bar = await page.locator(".nextbar").boundingBox();
    if (bar.height > 48) found.push(`1366 px: the title bar ${bar.height} px high`);
    const toolbarRows = await page.$$eval(".toolbar > *", (items) => new Set(items.filter((item) => item.offsetParent).map((item) => Math.round(item.getBoundingClientRect().top))).size);
    if (toolbarRows !== 1) found.push(`1366 px: the bar above the list has ${toolbarRows} lines`);
    // the phone: the device's name, address and time of reading show above the list
    await page.setViewportSize({ width: 390, height: 800 });
    await load(page, `${base}/?phone-device#/workspace`);
    await page.waitForSelector(".row[data-point], .row.group");
    // a page loaded from the memory has no time of reading yet: read the device again, once the
    // reading the reload started is done, or the click falls into it
    await page.waitForFunction(() => !document.querySelector(".status .dot.busy"), null, { timeout: 30000 });
    await page.click("button[data-act=reload]");
    await page.waitForFunction(() => /Read \d/.test(document.querySelector(".pagehead.keep")?.textContent ?? ""));
    const head = await page.locator(".pagehead.keep").innerText().catch(() => "");
    if (!/Read \d/.test(head)) found.push(`390 px: no time of the last reading above the list: ${head}`);
    if (!/\d+\.\d+\.\d+\.\d+/.test(head)) found.push(`390 px: no address of the device above the list: ${head}`);
    // the areas as one button with the current area's name: the list opens from it, and the bar folds
    const areasButton = page.locator(".areas-button");
    if (!(await areasButton.isVisible())) found.push("390 px: no Areas button");
    if (await page.locator(".tabs").isVisible()) found.push("390 px: the areas stand open without the button");
    if (await page.locator(".toolbar .seg").isVisible()) found.push("390 px: the views are buttons, not a select field");
    if (!(await page.locator(".toolbar #view-select").isVisible())) found.push("390 px: no select field for the views");
    await areasButton.click();
    if (!(await page.locator(".tabs a[href='#/watch']").isVisible())) found.push("390 px: Areas does not open the list of areas");
    if ((await page.locator(".side-foot a:visible").count()) !== 2) found.push("390 px: Settings and Help are not in the list of areas");
    await page.click(".tabs a[href='#/watch']");
    if (await page.locator(".tabs").isVisible()) found.push("390 px: the list of areas stays open after a choice");
    if (!/Watch list/.test(await areasButton.innerText())) found.push("390 px: the Areas button does not name the current area");
    // by keyboard: Enter opens the list with the focus kept on the button, Esc closes it, a choice
    // brings the focus back to the button, which then names the chosen area
    await areasButton.focus();
    await page.keyboard.press("Enter");
    if (!(await page.locator(".tabs a[href='#/problems']").isVisible())) found.push("390 px: Enter does not open the areas");
    if (await page.evaluate(() => document.activeElement?.id) !== "areas-button") found.push("390 px: opening the areas loses the focus");
    await page.keyboard.press("Escape");
    if (await page.locator(".tabs").isVisible()) found.push("390 px: Esc does not close the areas");
    await page.keyboard.press("Enter");
    await page.locator(".tabs a[href='#/problems']").focus();
    await page.keyboard.press("Enter");
    await page.waitForFunction(() => location.hash === "#/problems" && /problems/i.test(document.getElementById("areas-button")?.textContent ?? ""));
    if (await page.evaluate(() => document.activeElement?.id) !== "areas-button") found.push("390 px: a chosen area loses the focus");
    if (!/Site problems/.test(await areasButton.innerText())) found.push(`390 px: the Areas button does not name the area chosen by keyboard: ${await areasButton.innerText()}`);
    // the page of sites, opened from the site menu, is named in words
    await page.click(".head-toggle");
    await page.click("#site-switch");
    await page.click("#site-choice-all");
    await page.waitForFunction(() => location.hash === "#/sites");
    if (/tab\./.test(await areasButton.innerText())) found.push(`390 px: the Areas button shows a raw key on the sites page: ${await areasButton.innerText()}`);
    // the views as a select field: every view the buttons have, and choosing one filters the list
    await load(page, `${base}/?phone-views#/workspace`);
    await page.waitForSelector(".row[data-point], .row.group");
    const offered = await page.locator("#view-select option").evaluateAll((options) => options.map((option) => option.value));
    const buttons = await page.locator(".toolbar .seg [data-act=point-view]").evaluateAll((items) => items.map((item) => item.dataset.view));
    if (JSON.stringify(offered) !== JSON.stringify(buttons)) found.push(`390 px: the select offers ${offered} but the buttons ${buttons}`);
    await page.selectOption("#view-select", "faults");
    await page.waitForFunction(() => document.querySelector("#view-select").value === "faults");
    const shown = await page.locator(".row[data-point]").count();
    await page.selectOption("#view-select", "all");
    await page.waitForFunction(() => document.querySelector("#view-select").value === "all");
    if (await page.locator(".row[data-point]").count() <= shown) found.push("390 px: the views select does not filter the list");
    await page.setViewportSize({ width: 1366, height: 768 });
    if (await areasButton.isVisible()) found.push("1366 px: the Areas button shows on a desktop");
    assert.deepEqual([...new Set(found)], []);
  },
};
