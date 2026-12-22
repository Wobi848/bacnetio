import { assert, open, searchByApi } from "./helpers.mjs";

// What is asked about a kept site (delete) is addressed by its name, not by its place in a list
// that another window can reorder; and a site another window opens is followed completely.
const POLL_WAIT = 12000;

async function otherSite(api, name, devices) {
  const site = await api("site.json");
  await api("site.json", "POST", { ...site, name, scan: { ...site.scan, devices: site.scan.devices.slice(0, devices) } });
}

export default {
  name: "Another window opens or reorders sites: a delete asked stays with its site, the shown site is followed",
  async run({ page, base, api }) {
    await searchByApi(api);
    const first = (await api("sites"))[0].name;
    await otherSite(api, "Plant B", 1);
    await otherSite(api, "Plant C", 1);
    await api("sites/open", "POST", { name: first });
    await open(page, base, { area: "sites" });
    await page.waitForSelector(".sites .site.open");
    assert.equal(await page.locator(".sites .site").count(), 3);

    // "Delete" asked for Plant B; elsewhere another site is opened, which moves the rows
    await page.click(".site:has-text('Plant B') [data-act=site-ask-delete]");
    await page.waitForSelector("[data-act=site-delete]");
    await api("sites/open", "POST", { name: "Plant C" });
    await page.waitForFunction(() => document.querySelector(".sites .site.open")?.textContent.includes("Plant C"), null, { timeout: POLL_WAIT });
    // "Yes, delete" is still asked at Plant B's row, and deletes Plant B
    assert.equal(await page.locator(".site:has-text('Plant B') [data-act=site-delete]").count(), 1);
    await page.click("[data-act=site-delete]");
    await page.waitForFunction(() => !document.querySelector(".sites")?.textContent.includes("Plant B"), null, { timeout: POLL_WAIT });
    const left = (await api("sites")).map((site) => site.name).sort();
    assert.deepEqual(left, [first, "Plant C"].sort());

    // the shown site is now Plant C, with one device: the page shows what the server shows
    await page.evaluate(() => { location.hash = "#/workspace"; });
    await page.waitForFunction(() => document.querySelectorAll(".row[data-device]").length === 1, null, { timeout: POLL_WAIT });
    await api("sites/open", "POST", { name: first });
    await page.waitForFunction(() => document.querySelectorAll(".row[data-device]").length === 2, null, { timeout: POLL_WAIT });
  },
};
