import { assert, open, openDevice, searchByApi } from "./helpers.mjs";

// Following another window's site: the new list is taken only once the page shows that site's
// devices (a search in the other window delays it), and what was read of the old site's devices is
// forgotten, as when the person opens a site themselves.
const POLL_WAIT = 14000;

export default {
  name: "Another window opens a site while it still searches: the page waits, then shows it completely",
  async run({ page, base, api }) {
    await searchByApi(api);
    const first = (await api("sites"))[0].name;
    const site = await api("site.json");
    await api("site.json", "POST", { ...site, name: "Plant B", scan: { ...site.scan, devices: site.scan.devices.slice(0, 1) } });
    await api("sites/open", "POST", { name: first });
    await open(page, base, { area: "workspace" });
    await openDevice(page, "AHU-01");
    await page.evaluate(async () => {
      window.pageState = (await import("/store.js")).state;
      window.pageState.structure = { 1001: [] };
      window.pageState.bbmd = { 1001: { is_bbmd: true, bdt: [], fdt: [], bdt_note: null, fdt_note: null } };
      (await import("/store.js")).render();
    });
    assert.equal(await page.locator(".row[data-device], .node[data-act=tree-device]").count() > 1, true);

    // the other window has opened Plant B but its search still seems to run
    let searching = true;
    await page.route("**/api/scan", async (route) => {
      const response = await route.fetch();
      const body = await response.json();
      await route.fulfill({ response, json: searching ? { ...body, state: "running" } : body });
    });
    await api("sites/open", "POST", { name: "Plant B" });
    await page.waitForTimeout(7000);
    searching = false;
    await page.waitForFunction(() => window.pageState.sites.find((site) => site.open)?.name === "Plant B"
      && window.pageState.scan.devices.length === 1, null, { timeout: POLL_WAIT });
    assert.deepEqual(await page.evaluate(() => [window.pageState.structure, window.pageState.bbmd]), [{}, {}],
      "the structure and BBMD tables read at the old site are forgotten");
  },
};
