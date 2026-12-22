import { assert, open } from "./helpers.mjs";

// A technician picks the wrong file on the sites page: a cut off one, a list, another program's
// file. Each is refused in words of the page's language, the list of sites stays as it was, and
// none says BACnetIO itself is broken.
export default {
  name: "Importing a broken or foreign site file says so",
  async run({ page, base, api }) {
    await open(page, base, { area: "sites" });
    // the page draws the sites list a moment after it loads; a file chosen in between would go with the old input
    await page.waitForLoadState("networkidle");
    await page.waitForSelector("#site-file", { state: "attached" });
    const wrong = [
      ["cut-off.json", "{not json", "This is no BACnetIO site file: it cannot be read as JSON."],
      ["empty.json", "", "This is no BACnetIO site file: it cannot be read as JSON."],
      ["list.json", "[1,2]", "this is not a bacnetio site file"],
      ["null.json", "null", "this is not a bacnetio site file"],
      ["foreign.json", '{"name":5,"devices":"x"}', "this is not a bacnetio site file"],
      ["devices.json", '{"scan":{"devices":[{"instance":"a"}]}}', "this is not a bacnetio site file"],
    ];
    for (const [name, body, message] of wrong) {
      await page.evaluate(() => { document.querySelector("#toast").hidden = true; });
      await page.setInputFiles("#site-file", { name, mimeType: "application/json", buffer: Buffer.from(body) });
      await page.waitForFunction((text) => document.querySelector("#toast")?.textContent.includes(text), message, { timeout: 5000 });
      // the same file again must be heard too
      await page.setInputFiles("#site-file", []);
    }
    assert.deepEqual(await api("sites"), []);
  },
};
