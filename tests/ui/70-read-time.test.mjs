import { assert, open, openDevice, reload, searchInUi } from "./helpers.mjs";

const TIME = /^Read \d\d:\d\d( ·|$)/;
const titleFacts = (page) => page.textContent(".pagehead p");
// the facts lead with the count while the points are still being fetched
const waitForFacts = (page) => page.waitForFunction(() => /^Read \d/.test(document.querySelector(".pagehead p")?.textContent ?? ""));

// Points the server read before, shown to a page that did not see the reading, say when they were
// read: after loading the page anew, after a restart, and in the warning colour once old.
export default {
  name: "The age of points read before is shown",
  async run({ page, api, base, restart }) {
    await open(page, base);
    await searchInUi(page);
    await openDevice(page, "AHU-01");
    const { instance } = (await api("scan")).devices.find((device) => device.name === "AHU-01");
    const { read_ms: readMs } = await api(`devices/${instance}/points/last`);
    assert.ok(Math.abs(Date.now() - readMs) < 60000, `read just now: ${readMs}`);

    await reload(page);
    await waitForFacts(page);
    assert.match(await titleFacts(page), TIME);

    await restart();
    await reload(page);
    await waitForFacts(page);
    assert.match(await titleFacts(page), TIME);
    assert.equal((await api(`devices/${instance}/points/last`)).read_ms, readMs, "the time survives a restart");

    // the same answer twenty minutes old: the hint for old values
    await page.route("**/points/last", async (route) => {
      const response = await route.fetch();
      await route.fulfill({ response, json: { ...(await response.json()), read_ms: Date.now() - 20 * 60000 } });
    });
    await reload(page);
    await page.waitForSelector(".pagehead p .old");
    assert.match(await page.textContent(".pagehead p .old"), /20 min ago/);

    // points stored without a time show none
    await page.unroute("**/points/last");
    await page.route("**/points/last", async (route) => {
      const response = await route.fetch();
      const { read_ms: _, ...old } = await response.json();
      await route.fulfill({ response, json: old });
    });
    await reload(page);
    await page.waitForSelector(".row[data-point]");
    await page.waitForFunction(() => !document.querySelector(".status .dot.busy"));
    assert.doesNotMatch(await titleFacts(page), /Read/);

    // a new search and another site forget the points, and with them their time: values that come
    // then without a time of their own (a reading that breaks off) show none from before
    const { points } = await api(`devices/${instance}/points/last`);
    const forget = [
      () => page.click("button[data-act=find]"),
      async () => {
        await page.click(".side .site-switch");
        await page.click("[data-act=sites-all]");
        await page.click(".sites [data-act=site-open]");
      },
    ];
    await api("site.json", "POST", { ...(await api("site.json")), name: "Other plant" });
    for (const leave of forget) {
      await page.unrouteAll();
      await reload(page);
      await openDevice(page, "AHU-01");
      await waitForFacts(page);
      await page.click(".tabs a[data-act=tree-site]");
      await leave();
      await page.waitForFunction(() => document.querySelectorAll(".row[data-device]").length === 2 && !document.querySelector(".progress"));
      await page.route("**/points/last", (route) => route.fulfill({ json: null }));
      await page.route("**/read", (route) => route.fulfill(route.request().method() === "POST"
        ? { status: 202, body: "" }
        : { json: { state: "failed", error: "no answer", points, notes: [] } }));
      await page.click('.node[data-act=tree-device]:has-text("AHU-01")');
      await page.waitForSelector(".listwrap .row.group, .listwrap .row[data-point]");
      await page.waitForSelector(".listwrap .strips:has-text('no answer')");
      assert.doesNotMatch(await titleFacts(page), /Read/);
    }
  },
};
