import { assert, open, openDevice, reload, searchInUi } from "./helpers.mjs";

// A browser now and then loses a single request though bacnetio runs. While the page starts, one
// lost answer must not leave it without devices or points, or saying that bacnetio has ended.
export default {
  name: "One request lost while the page loads: devices and points come all the same",
  async run({ page, base }) {
    await open(page, base);
    await searchInUi(page);
    await openDevice(page, "AHU-01");
    for (const address of ["**/api/adapters", "**/api/scan", "**/points/last"]) {
      let asked = 0;
      await page.route(address, (route) => (asked++ ? route.continue() : route.abort()));
      await reload(page);
      await page.waitForSelector(".row[data-point]");
      assert.ok(asked >= 2, `${address} was lost and asked again`);
      assert.doesNotMatch(await page.textContent("body"), /not running/, address);
      await page.unroute(address);
    }
  },
};
