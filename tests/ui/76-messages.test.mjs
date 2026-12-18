import { assert, load, open } from "./helpers.mjs";

// The Messages view of the drawer and the dot of the status bar (docs/concept-app-window.md section
// 9.5): a warning bacnetio told is a dot until the view was open, the view lists the lines with the
// warning marked, and `#messages`, the address of the tray's *Show messages*, opens it. The server
// is asked for lines by a route that answers what a real start would have noted.
const LINES = [
  { id: 1, at: Date.now() - 5000, level: "info", text: "bacnetio is running at http://127.0.0.1:1/" },
  { id: 2, at: Date.now() - 4000, level: "warning", text: "Warning: cannot save the write log: disk full" },
];
const dot = (page) => page.locator("#status [data-act=messages-open]");

export default {
  name: "Messages view and the dot for new warnings",
  async run({ page, base }) {
    await page.route("**/api/messages*", (route) => route.fulfill({ json: { run: 1, next: 2, entries: LINES } }));
    await open(page, base, { area: "workspace" });
    await dot(page).waitFor();
    assert.equal(await page.isVisible("#activity"), false, "the dot does not open anything by itself");

    // the dot opens the drawer at the Messages view, the warning marked, and is gone
    await dot(page).click();
    await page.waitForSelector("#activity .msg-line");
    assert.equal(await page.locator("#activity .msg-line").count(), 2);
    assert.match(await page.locator("#activity .msg-line.warning").innerText(), /disk full/);
    assert.equal(await page.getAttribute("#activity [data-view=messages]", "aria-pressed"), "true");
    await page.waitForFunction(() => !document.querySelector("#status [data-act=messages-open]"));

    // Activity and Messages are two views of the one drawer
    await page.click("#activity [data-view=activity]");
    await page.waitForSelector("#activity .act-cols");
    assert.equal(await page.locator("#activity .msg-line").count(), 0);
    await page.click("#activity [data-view=messages]");
    await page.waitForSelector("#activity .msg-line");
    assert.ok(await page.isVisible("#activity [data-act=messages-copy]"));
    assert.ok(await page.isVisible("#activity [data-act=messages-save]"));

    // the address of the tray's menu opens the view at once, in a page that remembers nothing
    await page.evaluate(() => localStorage.removeItem("bacnetio.activity"));
    await load(page, `${base}/#messages`);
    await page.waitForSelector("#activity .msg-line");
    assert.equal(await page.locator("#activity .msg-line").count(), 2);
  },
};
