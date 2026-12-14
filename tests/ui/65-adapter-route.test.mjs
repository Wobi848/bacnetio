import { assert, open } from "./helpers.mjs";

// The chosen adapter does not reach the plant subnet: said below the adapter and after a search
// that found nothing, with the button that chooses the right one. There is one adapter here, so a
// second one and the answer on the route are faked.
const OTHER = { name: "wlan9", ip: "192.0.2.5", prefix_len: 24, kind: "wireless", default: false, description: null };

export default {
  name: "A wrong network adapter is said before and after a search",
  async run({ page, base }) {
    let loopback;
    await page.route("**/api/adapters", async (route) => {
      const adapters = await (await route.fetch()).json();
      loopback = adapters.find((adapter) => adapter.ip === "127.0.0.1");
      await route.fulfill({ json: [...adapters, OTHER] });
    });
    const asked = [];
    await page.route("**/api/adapters/route?*", async (route) => {
      asked.push(new URL(route.request().url()).searchParams.get("to"));
      await route.fulfill({ json: { ip: loopback.ip, name: loopback.name } });
    });
    await open(page, base);
    await page.click("#search-settings");
    const notice = page.locator("#adapter-route .strip");
    const chosen = () => page.$eval("#adapter", (select) => select.selectedOptions[0].textContent);
    const choose = (name) => page.selectOption("#adapter", { label: `${name.name} · ${name.ip}` });

    // the right one: nothing to say
    await page.waitForTimeout(700);
    assert.equal(await notice.count(), 0);

    await choose(OTHER);
    await notice.waitFor();
    assert.match(await notice.textContent(), new RegExp(`reached over ${loopback.name} · 127\\.0\\.0\\.1; chosen is wlan9 · 192\\.0\\.2\\.5`));

    // an unfinished address says nothing, and typing keeps the field
    await page.fill("#subnet", "10.20.0.");
    assert.equal(await notice.count(), 0);
    await page.locator("#subnet").pressSequentially("0/24");
    await notice.waitFor();
    assert.equal(await page.evaluate(() => document.activeElement.id), "subnet");
    assert.equal(asked.at(-1), "10.20.0.0/24");
    // a new complete address keeps the notice until its own answer is there
    // the page keeps an answer and fills the notice in one step, a moment after the response
    // fetched ahead: waitForFunction would take the promise of an import for true
    await page.evaluate(async () => { window.pageState = (await import("/store.js")).state; });
    const answered = (to) => page.waitForFunction((address) => window.pageState.route.to === address, to);
    await page.fill("#subnet", "10.21.0.0/24");
    assert.equal(await notice.count(), 1);
    await answered("10.21.0.0/24");
    assert.equal(asked.at(-1), "10.21.0.0/24");
    assert.equal(await notice.count(), 1);
    // the BBMD counts before the subnet
    await page.fill("#bbmd", "10.30.0.1");
    await answered("10.30.0.1");
    assert.equal(await notice.count(), 1);
    assert.equal(asked.at(-1), "10.30.0.1");

    await page.click("#adapter-route [data-act=use-route-adapter]");
    assert.match(await chosen(), /127\.0\.0\.1/);
    assert.equal(await notice.count(), 0);

    // after a search that found nothing, without the dialog
    await choose(OTHER);
    await page.click(".search-settings [data-act=close-menu]");
    await page.route("**/api/scan", (route) => route.fulfill(route.request().method() === "GET"
      ? { json: { state: "done", devices: [], notes: [{ code: "no_answer", text: "No device answered." }], routers: [], refused: [] } }
      : { status: 202, body: "" }));
    // the search itself is faked: the server has no adapter with the second one's address
    await page.click("#next");
    const strip = page.locator(".listwrap .strips .strip.note", { has: page.locator("[data-act=use-searched-adapter]") });
    await strip.waitFor();
    // before the general hints, which stay
    assert.equal(await page.locator(".listwrap .strips .strip.note").count(), 2);
    assert.match(await page.locator(".listwrap .strips .strip.note").first().textContent(), /Switch adapter/);
    await strip.locator("[data-act=use-searched-adapter]").click();
    await page.waitForFunction(() => !document.querySelector("[data-act=use-searched-adapter]"));
    assert.equal(await page.locator(".listwrap .strips .strip.note").count(), 1);
  },
};
