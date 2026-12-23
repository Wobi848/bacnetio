import { assert, load, open, openFold, reload, showSite } from "./helpers.mjs";

// The timeout and retries go with every search from the search settings, and a device keeps its
// own with the site, also after a restart (docs/concept-mstp.md, "Waiting for answers").
export default {
  name: "Waiting for answers: search settings and one device",
  async run({ page, base, restart }) {
    await open(page, base);
    await page.click("#search-settings");
    await openFold(page, "slow");
    assert.equal(await page.getAttribute("#search-timeout", "placeholder"), "2");
    // the explanation says what the timeout counts for, once the explanations are shown
    await page.click("#explanations");
    assert.match(await page.textContent(".search-settings"), /counts for the whole answer/);
    // out of the limits: said in words, and no search
    await page.fill("#search-timeout", "99");
    await page.click(".search-settings button[data-act=find]");
    await page.waitForSelector("#toast:has-text('from 0.5 to 60 s')");
    await page.fill("#search-timeout", "4");
    await page.fill("#search-retries", "2");
    const [request] = await Promise.all([
      page.waitForRequest((sent) => sent.url().endsWith("/api/scan") && sent.method() === "POST"),
      page.click(".search-settings button[data-act=find]"),
    ]);
    assert.equal(request.postDataJSON().timeout_ms, 4000);
    assert.equal(request.postDataJSON().retries, 2);
    await page.waitForFunction(() => document.querySelectorAll(".row[data-device]").length === 2 && !document.querySelector(".progress"), null, { timeout: 30000 });

    await page.click(".row[data-device]:has-text('AHU-01')");
    await page.waitForFunction(() => /Waiting for answers/.test(document.querySelector(".detail").textContent));
    assert.match(await page.textContent(".detail"), /as in the search settings/);
    await page.click("button[data-act=timing-edit]");
    await page.fill("#device-timeout", "8");
    await page.fill("#device-retries", "0");
    await page.click("button[data-act=timing-save]");
    // the connection was opened with 4 s: the 8 s apply in full from the next search
    await page.waitForSelector("#toast:has-text('search again so the timeout applies in full')");
    await page.waitForSelector(".device-timing[data-timeout-ms='8000'][data-retries='0']");

    await restart();
    await reload(page);
    await page.waitForSelector(".side-card", { state: "attached" });
    await showSite(page);
    await page.click(".row[data-device]:has-text('AHU-01')");
    await page.waitForSelector(".device-timing[data-timeout-ms='8000']");
    assert.equal(await page.inputValue("#search-timeout").catch(() => null), null, "the search settings are closed");
    await page.click("button[data-act=timing-edit]");
    assert.equal(await page.inputValue("#device-timeout"), "8");
    await page.click("button[data-act=timing-clear]");
    await page.waitForSelector(".device-timing[data-timeout-ms=''][data-retries='']");
    assert.match(await page.textContent(".detail"), /as in the search settings/);
    // the search settings stay in this browser
    await page.click("#search-settings");
    assert.equal(await page.inputValue("#search-timeout"), "4");
    // the button's long German label stays inside the details beside the list at 1366 px
    await page.keyboard.press("Escape");
    await page.setViewportSize({ width: 1366, height: 900 });
    await page.evaluate(() => localStorage.setItem("bacnetio.language", "de"));
    await load(page, `${base}/?de#/workspace`);
    await showSite(page);
    await page.click(".row[data-device]:has-text('AHU-01')");
    await page.waitForSelector("button[data-act=timing-edit]");
    const inside = await page.$eval("button[data-act=timing-edit]", (button) => button.getBoundingClientRect().right <= button.closest(".detail").getBoundingClientRect().right + 1);
    assert.ok(inside, "Timeout und Wiederholungen setzen stays inside the details");
  },
};
