import { assert, open } from "./helpers.mjs";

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
    await page.waitForFunction(() => /\d+\.\d+\.\d+/.test(document.querySelector(".card .figure")?.textContent ?? ""));
    const sizes = await page.evaluate(() => ({
      figure: getComputedStyle(document.querySelector(".card .figure")).fontSize,
      text: getComputedStyle(document.querySelector(".card .update-status")).fontSize,
      head: getComputedStyle(document.querySelector(".card h2")).textTransform,
    }));
    assert.equal(sizes.figure, sizes.text);
    assert.equal(sizes.head, "none");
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
    await page.reload();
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
    await page.goto(`${base}/?lang=fr#/settings`);
    await page.waitForSelector(".side-card", { state: "attached" });
    assert.equal(await page.textContent(".pagehead h1"), "Réglages");
  },
};
