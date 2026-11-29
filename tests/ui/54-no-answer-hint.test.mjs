import { assert, open, searchInUi, showSite } from "./helpers.mjs";

// A device that answered Who-Is but whose requests run into the timeout: the hint says so, in its
// details and in the problems, behind a router also that the router may not pass directed requests.
// No simulator stays silent to requests, so the search result shown is changed on its way to the page.
export default {
  name: "Hint for a device that answers the search but not requests",
  async run({ page, base }) {
    await page.route("**/api/scan", async (route) => {
      if (route.request().method() !== "GET") return route.continue();
      const response = await route.fetch();
      const scan = await response.json();
      const controller = scan.devices?.find((device) => device.name === "DDC4000_#21");
      if (controller) {
        // on loopback the simulator is found by asking its address, not by the broadcast
        controller.found_by = "who_is";
        controller.network = 36;
        controller.mac = "12";
        controller.objects = { read: 0, total: null, done: false, error: "cannot read the length of the object list: BACnet abort: reason=10", silent: true, types: {} };
      }
      await route.fulfill({ response, json: scan });
    });
    await open(page, base);
    await searchInUi(page);
    await page.click(".row[data-device]:has-text('DDC4000_#21')");
    await page.waitForSelector(".detail .no-answer");
    const hint = await page.textContent(".detail .no-answer");
    assert.match(hint, /Answers the search, but not requests/);
    assert.match(hint, /«Waiting for answers» in its details: «Timeout \(s\)»/);
    assert.match(hint, /«Read object list» under «Object list»/);
    assert.match(hint, /router may not pass directed requests/);
    // the controls it names are in the details
    assert.ok(await page.isVisible(".detail .device-timing"));
    assert.ok(await page.isVisible(".detail button[data-act=list-scan]"));
    // the device that answers has none
    await showSite(page);
    await page.click(".row[data-device]:has-text('AHU-01')");
    await page.waitForFunction(() => document.querySelector(".detail .dhead")?.textContent.includes("AHU-01"));
    assert.equal(await page.locator(".detail .no-answer").count(), 0);

    await page.keyboard.press("2");
    await page.click(".tabs a[data-area=problems]");
    await page.waitForSelector(".row.problem .no-answer");
    assert.equal(await page.locator(".row.problem .no-answer").count(), 1);
    assert.match(await page.textContent(".row.problem .no-answer"), /Answers the search, but not requests/);
    assert.doesNotMatch(await page.textContent("body"), /Offline/);
  },
};
