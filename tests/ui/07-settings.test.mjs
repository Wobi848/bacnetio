import { assert, load, open, reload } from "./helpers.mjs";

// Language, theme, accent colour and background apply at once and stay after a reload.
export default {
  name: "Settings: language and theme",
  async run({ page, base }) {
    await open(page, base, { area: "settings" });
    // no next step on this page, so nothing on it is filled: a chosen choice is light, every tool quiet
    const filled = await page.$$eval(".work button, .work a, .work label.button", (controls) => controls.filter((control) => {
      const ground = getComputedStyle(control).backgroundColor;
      const accent = getComputedStyle(document.documentElement).getPropertyValue("--accent").trim();
      const probe = document.createElement("span");
      probe.style.color = accent;
      document.body.append(probe);
      const accentColor = getComputedStyle(probe).color;
      probe.remove();
      return ground === accentColor;
    }).map((control) => control.textContent.trim()));
    assert.deepEqual(filled, []);
    // the version in normal text size, once bacnetio has said which it is; heads in sentence case
    await page.waitForFunction(() => /\d+\.\d+\.\d+/.test(document.querySelector(".setting .figure")?.textContent ?? ""));
    const sizes = await page.evaluate(() => ({
      figure: getComputedStyle(document.querySelector(".setting .figure")).fontSize,
      text: getComputedStyle(document.querySelector(".setting .update-status")).fontSize,
      head: getComputedStyle(document.querySelector(".settings-group h2")).textTransform,
    }));
    assert.equal(sizes.figure, sizes.text);
    assert.equal(sizes.head, "none");
    // one list in groups, in the order of use, each row with its name and its control
    const groups = await page.$$eval(".settings-group h2", (heads) => heads.map((head) => head.textContent));
    assert.deepEqual(groups, ["Look", "Program", "Extensions", "AI access", "Tools"]);
    // the SC key row exists only in a build with BACnet/SC
    const rows = (await page.$$eval(".setting-name", (names) => names.map((name) => name.textContent))).filter((name) => name !== "BACnet/SC key");
    assert.deepEqual(rows, ["Language", "Theme", "Accent colour", "Background", "Version", "Look for new versions", "AI access", "The AI may propose writes", "What the AI did", "Capture for Wireshark", "Keyboard shortcuts"]);
    // the keys: the way to the help
    assert.equal(await page.locator(".setting button[data-act=help-guide][data-guide=keys]").count(), 1);
    // the long explanation is open on a first visit; folded by hand it stays folded after a reload, in its own key
    assert.match(await page.textContent("#settings-program"), /GitHub sees the internet address of this device/);
    await page.click("#settings-program .fold-button");
    assert.equal(await page.locator("#settings-program .setting-more").count(), 0);
    assert.match(await page.evaluate(() => localStorage.getItem("bacnetio.settingsFolds")), /"program":false/);
    await reload(page);
    await page.waitForSelector(".side-card", { state: "attached" });
    assert.equal(await page.locator("#settings-program .setting-more").count(), 0);
    assert.match(await page.textContent("#settings-look"), /Automatic takes the language/, "the hint stays");
    assert.equal(await page.locator("#settings-tools .setting-more").count(), 1, "another group is still open");
    await page.click("#settings-program .fold-button");
    assert.equal(await page.locator("#settings-program .setting-more").count(), 1);
    // from 1000 px a list of the groups jumps to one and marks the one in view; on the phone there is none
    await page.setViewportSize({ width: 390, height: 800 });
    assert.equal(await page.locator(".settings-nav").isVisible(), false);
    await page.setViewportSize({ width: 1200, height: 500 });
    assert.deepEqual(await page.$$eval(".settings-nav button", (buttons) => buttons.map((button) => button.textContent)), ["Look", "Program", "Extensions", "AI access", "Tools"]);
    assert.equal(await page.getAttribute(".settings-nav [data-group=look]", "aria-current"), "true");
    await page.click(".settings-nav [data-group=tools]");
    assert.equal(await page.getAttribute(".settings-nav [data-group=tools]", "aria-current"), "true");
    assert.equal(await page.locator(".settings-nav [aria-current]").count(), 1);
    await page.waitForFunction(() => document.querySelector(".settings-page").scrollTop > 0);
    // scrolling by hand counts again once the jump has settled
    await page.waitForTimeout(800);
    await page.evaluate(() => { document.querySelector(".settings-page").scrollTop = 0; });
    await page.waitForSelector(".settings-nav [data-group=look][aria-current=true]", { timeout: 3000 });
    // the list stays in the window at the end of the page, and a new visit starts at the first group
    await page.click(".settings-nav [data-group=tools]");
    await page.evaluate(() => { const page = document.querySelector(".settings-page"); page.scrollTop = page.scrollHeight; });
    const navBox = await page.locator(".settings-nav").boundingBox();
    assert.ok(navBox.y >= 0 && navBox.y + navBox.height <= 500, "the list of groups stays in the window");
    await page.click("a[data-area=help]");
    await page.click("a[data-area=settings]");
    await page.waitForSelector(".settings-nav [data-group=look][aria-current=true]", { timeout: 3000 });
    assert.equal(await page.locator(".settings-nav [aria-current]").count(), 1);
    await page.setViewportSize({ width: 1280, height: 720 });
    await page.click("button[data-code=de]");
    assert.equal(await page.textContent(".pagehead h1"), "Einstellungen");
    await page.click("button[data-theme=dark]");
    assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), "dark");
    await page.click("button[data-accent=crimson]");
    assert.equal(await page.evaluate(() => document.documentElement.dataset.accent), "crimson");
    // only the backgrounds of the theme shown are offered, and each theme keeps its own
    const offered = () => page.$$eval("button[data-act=background]", (buttons) => buttons.map((button) => button.dataset.background));
    await page.click("button[data-theme=light]");
    assert.deepEqual(await offered(), ["white", "grey", "warm"]);
    await page.click("button[data-act=background][data-background=warm]");
    await page.click("button[data-theme=dark]");
    assert.deepEqual(await offered(), ["navy", "graphite", "black"]);
    await page.click("button[data-act=background][data-background=graphite]");
    assert.equal(await page.evaluate(() => document.documentElement.dataset.background), "graphite");
    assert.equal(await page.evaluate(() => getComputedStyle(document.body).backgroundColor), "rgb(19, 20, 22)");
    await reload(page);
    await page.waitForSelector(".side-card", { state: "attached" });
    assert.equal(await page.textContent(".pagehead h1"), "Einstellungen");
    assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), "dark");
    assert.equal(await page.evaluate(() => document.documentElement.dataset.accent), "crimson");
    assert.equal(await page.evaluate(() => document.documentElement.dataset.background), "graphite");
    await page.click("button[data-theme=light]");
    assert.equal(await page.evaluate(() => document.documentElement.dataset.background), "warm");
    // Automatic: the set follows the system's theme, also while the page is open
    await page.emulateMedia({ colorScheme: "light" });
    await page.click("button[data-theme=auto]");
    assert.deepEqual(await offered(), ["white", "grey", "warm"]);
    await page.emulateMedia({ colorScheme: "dark" });
    await page.waitForSelector("button[data-act=background][data-background=graphite][aria-pressed=true]");
    assert.deepEqual(await offered(), ["navy", "graphite", "black"]);
    // all five languages are in the menu; ?lang= still opens one for a review
    const menu = await page.$$eval("button[data-code]", (buttons) => buttons.map((button) => button.dataset.code));
    assert.deepEqual(menu, ["auto", "en", "de", "fr", "it", "es"]);
    await load(page, `${base}/?lang=fr#/settings`);
    await page.waitForSelector(".side-card", { state: "attached" });
    assert.equal(await page.textContent(".pagehead h1"), "Réglages");
  },
};
