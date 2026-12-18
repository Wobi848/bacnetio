import { assert, open, openDevice, searchByApi, tool } from "./helpers.mjs";

// What the AI does, visible in the activity (docs/concept-ai-activity.md): each line says who
// asked; an AI's call is a head with its requests below; Only AI shows just those; the settings
// list the latest calls with a way to all of them; what the AI reads reaches the open device
// without taking the focus or what is typed.

const supplyAir = ".row[data-point='0:1'] .value";
const number = (text) => text.match(/-?\d+(\.\d+)?/)?.[0];

/** Asks the AI's read_property of the supply air until it reads another value than `shown`; that value. */
async function aiReadsAnotherValue(base, shown) {
  // near a turn of its sine wave a temperature can stand still for a while
  for (let round = 0; round < 60; round++) {
    const answer = await tool(base, "read_property", { device: 1001, type: 0, instance: 1, property: "present-value" });
    assert.equal(answer.isError, false, JSON.stringify(answer));
    const value = number(JSON.parse(answer.content[0].text).value);
    if (value !== shown) return value;
    // the simulator moves its temperatures every 5 s
    await new Promise((done) => setTimeout(done, 1000));
  }
  throw new Error(`the supply air stayed at ${shown}`);
}

export default {
  name: "AI activity: source column, call heads, Only AI, the short view and AI reads in the page",
  async run({ page, base, api }) {
    await searchByApi(api);
    await api("ai-access", "POST", { on: true });
    await open(page, base, { area: "workspace" });
    await openDevice(page, "AHU-01");
    await page.waitForSelector(supplyAir);
    const shown = number(await page.textContent(supplyAir));

    // the person types in the filter; the AI's read reaches the row without taking either away
    await page.click("#filter");
    await page.keyboard.type("Supply");
    const read = await aiReadsAnotherValue(base, shown);
    await page.waitForFunction(([selector, value]) => document.querySelector(selector)?.textContent.includes(value), [supplyAir, read], { timeout: 15000 });
    assert.equal(await page.evaluate(() => document.activeElement?.id), "filter");
    assert.equal(await page.inputValue("#filter"), "Supply");
    await page.fill("#filter", "");

    // the drawer: a column Source, the AI's call as a head with its request below
    await page.click("#status .state");
    await page.waitForSelector("#activity .act-cols");
    assert.match(await page.textContent("#activity .act-cols"), /Time\s*Source\s*Device\s*What\s*Took\s*Result/);
    const head = page.locator("#activity .act-call:has-text('read_property')").first();
    await head.waitFor({ timeout: 10000 });
    assert.equal((await head.locator(".act-source").textContent()).trim(), "AI");
    assert.match(await head.locator(".act-asked").textContent(), /read_property Read property · 1 request/);
    assert.equal((await head.locator(".act-result").textContent()).trim(), "ok");
    const request = page.locator(`#activity .act-line.act-child`).first();
    assert.match(await request.textContent(), /ReadProperty Analog input 1 present-value/);
    assert.equal(await head.getAttribute("aria-expanded"), "true", "one request: open");
    // the reading the person started is theirs
    assert.equal((await page.locator("#activity .act-line:not(.act-child):has-text('ReadPropertyMultiple') .act-source").first().textContent()).trim(), "By hand");
    // a click folds the call to its head, another opens it
    const id = await head.getAttribute("data-line");
    const requestsShown = await page.locator("#activity .act-child").count();
    await head.click();
    await page.waitForSelector(`#act-line-${id}[aria-expanded=false]`);
    assert.equal(await page.locator("#activity .act-child").count(), requestsShown - 1);
    await page.click(`#act-line-${id}`);
    await page.waitForSelector(`#act-line-${id}[aria-expanded=true]`);

    // Only AI: the AI's calls and their requests, nothing else
    await page.click("#activity [data-act=activity-ai]");
    const lines = page.locator("#activity .act-lines .act-line");
    assert.ok(await lines.count() > 0);
    assert.equal(await page.locator("#activity .act-lines .act-line:not(.act-call):not(.act-child)").count(), 0);
    await page.click("#activity [data-act=activity-ai]");
    await page.click("#activity [data-act=activity-close]");

    // the settings: the latest five calls, and a way to all of them in the activity
    await page.goto(`${base}/#/settings`);
    await page.waitForSelector("#settings-ai .ai-calls");
    const calls = await page.locator("#settings-ai .ai-calls dd").allTextContents();
    assert.ok(calls.length >= 1 && calls.length <= 5, calls.join(" | "));
    assert.match(calls[0], /read_property.*ok/);
    await page.click("#settings-ai [data-act=ai-show-activity]");
    await page.waitForSelector("#activity [data-act=activity-ai][aria-pressed=true]");
    assert.equal(await page.locator("#activity .act-lines .act-line:not(.act-call):not(.act-child)").count(), 0);

    // at phone width the lines fit
    await page.setViewportSize({ width: 390, height: 844 });
    await page.waitForFunction(() => document.getElementById("activity").getBoundingClientRect().width === 390);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= 390), "sideways scrolling");
    // measured in the page in one go: the live activity may draw its rows anew between finding and measuring
    await page.waitForFunction(() => {
      const box = document.querySelector("#activity .act-call")?.getBoundingClientRect();
      return box && box.width > 0 && box.x >= 0 && box.right <= 391;
    });
    await page.click("#activity [data-act=activity-close]");
    await api("ai-access", "POST", { on: false });
  },
};
