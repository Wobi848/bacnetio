import { mkdtempSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { crc32 } from "node:zlib";
import { assert, open, openDevice, reload, searchInUi, showSite } from "./helpers.mjs";

// A plugin is installed from its file, runs in a sandbox, asks only what plugin API 1 answers,
// marks a device and a point, and goes again when switched off and removed. A plugin as a package
// loads its own files beside its page and still reaches nothing else.
const PLUGIN = fileURLToPath(new URL("./fixtures/test.bacnetio-plugin.html", import.meta.url));
const PACKAGE = fileURLToPath(new URL("./fixtures/test-package", import.meta.url));

/** Every file below `dir`, with its path inside it. */
function filesIn(dir, prefix = "") {
  return readdirSync(dir).sort().flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? filesIn(path, `${prefix}${name}/`) : [[`${prefix}${name}`, readFileSync(path)]];
  });
}

/** The folder as a ZIP (stored, not compressed), as a ZIP program makes it from the plugin's folder. */
function zipped(dir) {
  const local = [];
  const central = [];
  let offset = 0;
  for (const [path, content] of filesIn(dir)) {
    const name = Buffer.from(path);
    const header = Buffer.alloc(30);
    header.writeUInt32LE(0x04034b50, 0);
    header.writeUInt16LE(20, 4);
    header.writeUInt32LE(crc32(content), 14);
    header.writeUInt32LE(content.length, 18);
    header.writeUInt32LE(content.length, 22);
    header.writeUInt16LE(name.length, 26);
    const entry = Buffer.alloc(46);
    entry.writeUInt32LE(0x02014b50, 0);
    entry.writeUInt16LE(20, 4);
    entry.writeUInt16LE(20, 6);
    header.copy(entry, 16, 14, 26);
    entry.writeUInt16LE(name.length, 28);
    entry.writeUInt32LE(offset, 42);
    local.push(header, name, content);
    central.push(entry, name);
    offset += header.length + name.length + content.length;
  }
  const directory = Buffer.concat(central);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(central.length / 2, 8);
  end.writeUInt16LE(central.length / 2, 10);
  end.writeUInt32LE(directory.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...local, directory, end]);
}

export default {
  name: "Plugins: install, ask, mark, switch off, remove",
  async run({ page, base }) {
    await open(page, base, { area: "workspace" });
    await searchInUi(page);
    await page.click("a.settings-link");
    assert.match(await page.textContent(".setting:has(#plugin-file)"), /No extension installed/);
    await page.setInputFiles("#plugin-file", PLUGIN);
    await page.waitForSelector(".plugins .plugin:has-text('Test plugin')");

    await page.click(".tabs a:has-text('Test plugin')");
    const frame = page.frameLocator("iframe.plugin-frame");
    await frame.locator("#done").waitFor({ timeout: 30000 });
    assert.equal(await frame.locator("#failed").count(), 0);
    assert.equal(await frame.locator("#language").textContent(), "en");
    assert.equal(await frame.locator("#accent").textContent(), "given");
    assert.ok(Number(await frame.locator("#devices").textContent()) > 1);
    assert.ok(Number(await frame.locator("#objects").textContent()) > 5);
    assert.equal(await frame.locator("#properties").textContent(), "read");
    assert.match(await frame.locator("#kept").textContent(), /^\{"seen":\d+\}$/);
    assert.equal(await frame.locator("#marked").textContent(), "2");
    assert.equal(await frame.locator("#named").textContent(), "2");
    // the sandbox: no way to the server, and no question that writes
    assert.equal(await frame.locator("#server").textContent(), "blocked");
    assert.equal(await frame.locator("#write").textContent(), "unknown question write");
    assert.ok(await page.isHidden("#work"));

    // a reload on the plugin's page starts it at once; it still gets the devices, not an empty list
    await reload(page);
    await page.frameLocator("iframe.plugin-frame").locator("#done").waitFor({ timeout: 30000 });
    assert.ok(Number(await page.frameLocator("iframe.plugin-frame").locator("#devices").textContent()) > 1);

    // the plugin hands the user a file
    const [download] = await Promise.all([page.waitForEvent("download"), page.frameLocator("iframe.plugin-frame").locator("#report").click()]);
    assert.equal(download.suggestedFilename(), "test-report.csv");

    // started with bacnetio: on another page after a reload the marks are there without opening it
    await page.click(".tabs a[data-area=workspace]");
    await reload(page);
    // the marks show in bacnetio's own lists, with the plugin's label and state, or its name
    const device = page.locator(".node[data-act=tree-device]:has-text('AHU-01') .chip.mark.ok");
    await device.waitFor();
    assert.equal(await device.textContent(), "Test ✓");
    await openDevice(page, "AHU-01");
    const row = page.locator(".row[data-point]:has-text('Outdoor air temp') .chip.mark.bad");
    assert.equal(await row.textContent(), "Test plugin");
    assert.equal(await row.getAttribute("title"), "Test plugin: Object note");

    // the priority grid takes the plugin's names before BACnet's own, and says whose they are
    await page.click(".row[data-point]:has-text('Heating valve')");
    await page.click("button[data-act=priority-grid]");
    await page.waitForSelector(".slots .slot");
    assert.equal(await page.textContent(".slots .slot:nth-child(8) .who"), "Manual test");
    assert.equal(await page.textContent(".slots .slot:nth-child(9) .who"), "Free test");
    assert.equal(await page.getAttribute(".slots .slot:nth-child(8)", "title"), "Manual test (Test plugin)");

    // a search after the plugin started reaches its open page without a reload
    await page.click(".tabs a:has-text('Test plugin')");
    await page.frameLocator("iframe.plugin-frame").locator("#done").waitFor({ timeout: 30000 });
    await showSite(page);
    await searchInUi(page);
    await page.click(".tabs a:has-text('Test plugin')");
    await page.frameLocator("iframe.plugin-frame").locator("#heard").waitFor();

    // the same plugin again: asked before it is replaced
    await page.click("a.settings-link");
    await page.setInputFiles("#plugin-file", PLUGIN);
    await page.waitForSelector("text=Test plugin is installed already");
    await page.click("button[data-act=plugin-replace-yes]");
    await page.waitForSelector("button[data-act=plugin-replace-yes]", { state: "detached" });

    // switched off: no entry, no frame, no marks
    await page.click("button[data-act=plugin-switch][data-on=false]");
    await page.waitForSelector(".tabs a:has-text('Test plugin')", { state: "detached" });
    assert.equal(await page.locator("iframe.plugin-frame").count(), 0);
    await page.click(".tabs a[data-area=workspace]");
    assert.equal(await page.locator(".chip.mark").count(), 0);

    await page.click("a.settings-link");
    // removing asks in a dialog, the focus in it
    await page.click("button[data-act=plugin-remove]");
    await page.waitForSelector(".modal .modal-box:has-text('Remove Test plugin')");
    assert.ok(await page.evaluate(() => document.querySelector(".modal-box").contains(document.activeElement)));
    await page.click("button[data-act=plugin-remove-yes]");
    await page.waitForSelector("text=No extension installed");

    // a package: its page loads its script file and reads a data file of its own, nothing more
    await page.setInputFiles("#plugin-file", { name: "test.bacnetio-plugin", mimeType: "application/zip", buffer: zipped(PACKAGE) });
    await page.waitForSelector(".plugins .plugin:has-text('Package plugin')");
    await page.click(".tabs a:has-text('Package plugin')");
    const packaged = page.frameLocator("iframe.plugin-frame");
    await packaged.locator("#done").waitFor({ timeout: 30000 });
    assert.equal(await packaged.locator("#failed").count(), 0);
    assert.equal(await packaged.locator("#script").textContent(), "loaded after ran");
    assert.equal(await packaged.locator("#module").textContent(), "imported");
    // its files are served under the token bacnetio's page was given, not at a guessable address
    const src = await page.getAttribute("iframe.plugin-frame", "src");
    assert.match(src, /^\/api\/plugins\/package\/files\/[0-9a-f]{32}\/index\.html$/);
    assert.equal((await page.request.get(`${base}/api/plugins/package/files/index.html`)).status(), 404);
    assert.equal(await packaged.locator("#text").textContent(), "Hello from a file");
    assert.equal(await packaged.locator("#outside").textContent(), "not a file of the plugin: ../../info");
    assert.equal(await packaged.locator("#server").textContent(), "blocked");

    // its icon: a mask over the text colour, never the file's markup in the page, so its script is
    // dead; it takes the colours of the built-in icons, and the puzzle piece stays for a plugin
    // without one and for an icon that does not load
    const icon = ".tabs a[data-area='plugin/package'] .nav-i";
    assert.equal(await page.locator(`${icon}.plugin-icon`).count(), 1);
    assert.equal(await page.locator(".tabs a[data-area='plugin/package'] svg").count(), 0);
    // found and measured in one step: a redraw in between would leave an element without a style
    const colours = (selector) => page.evaluate((found) => {
      const style = getComputedStyle(document.querySelector(found));
      return { color: style.color, mask: style.getPropertyValue("mask-image") || style.getPropertyValue("-webkit-mask-image"), width: style.width, mark: style.backgroundColor };
    }, selector);
    const active = await colours(icon);
    assert.match(active.mask, /\/api\/plugins\/package\/files\/[0-9a-f]{32}\/icon\.svg/);
    assert.equal(active.width, "18px");
    assert.equal(active.mark, active.color);
    assert.equal(await page.evaluate(() => window.__iconRan), undefined);
    const accent = await page.evaluate(() => { const probe = document.createElement("i"); probe.style.color = "var(--accent)"; document.body.append(probe); const color = getComputedStyle(probe).color; probe.remove(); return color; });
    assert.equal(active.color, accent, "the current entry is in the accent as the built-in ones");
    await page.click(".tabs a[data-area=workspace]");
    await page.hover(icon);
    const resting = await colours(icon);
    assert.equal(resting.mark, resting.color);
    assert.notEqual(resting.color, active.color);
    assert.equal(resting.color, (await colours(".tabs a[data-area=log] .nav-i")).color);
    await page.evaluate(() => localStorage.setItem("bacnetio.theme", "dark"));
    await reload(page);
    await page.waitForSelector(icon);
    const dark = await colours(icon);
    assert.equal(dark.mark, dark.color);
    assert.notEqual(dark.color, resting.color);
    assert.equal(dark.color, (await colours(".tabs a[data-area=log] .nav-i")).color);
    await page.click("a.settings-link");
    await page.waitForSelector(".plugins .plugin:has-text('Package plugin') .plugin-icon");

    // an icon that is no picture: the puzzle piece
    const broken = mkdtempSync(join(tmpdir(), "bacnetio-icon-"));
    writeFileSync(join(broken, "manifest.json"), JSON.stringify({ id: "broken-icon", name: "Broken icon", version: "1", api: 1, icon: "icon.svg" }));
    writeFileSync(join(broken, "index.html"), "<p>x</p>");
    writeFileSync(join(broken, "icon.svg"), "this is not a picture");
    await page.setInputFiles("#plugin-file", { name: "broken.bacnetio-plugin", mimeType: "application/zip", buffer: zipped(broken) });
    await page.waitForSelector(".tabs a[data-area='plugin/broken-icon'] svg.nav-i");
    assert.equal(await page.locator(".tabs a[data-area='plugin/broken-icon'] .plugin-icon").count(), 0);
    // a single page has none: the puzzle piece
    await page.setInputFiles("#plugin-file", PLUGIN);
    await page.waitForSelector(".tabs a[data-area='plugin/test'] svg.nav-i");
  },
};
