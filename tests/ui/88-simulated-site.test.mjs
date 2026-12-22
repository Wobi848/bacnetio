import { spawn } from "node:child_process";
import { once } from "node:events";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { assert, open, openDevice, searchInUi, showSite } from "./helpers.mjs";

const port = "48940";
const routerA = `127.0.1.47:${port}`;
const routerC = `127.0.1.49:${port}`;
const rooms = [
  [11, 18, 1101], [11, 19, 1102], [11, 20, 1103], [11, 21, 1104], [11, 22, 1105], [11, 23, 1106],
  [11, 24, 4194303], [11, 25, 4194303], [11, 26, 1190],
  [12, 18, 1201], [12, 19, 1202], [12, 20, 1203], [12, 21, 1204],
  [42, 18, 4201], [42, 19, 4202], [42, 20, 1190], [42, 18, 4251], [42, 19, 4252],
];

async function waitForSite(site) {
  await once(site, "spawn");
  const lines = createInterface({ input: site.stdout, signal: AbortSignal.timeout(10000) });
  for await (const line of lines) {
    if (line.startsWith("Simulated site:")) return;
  }
  throw new Error("Simulated site did not announce its routers");
}

async function search(page, base) {
  await open(page, base, { area: "workspace" });
  await page.click("#search-settings");
  await page.fill("#subnet", "127.0.1.0/24");
  await page.fill("#port", port);
  await page.fill("#bbmd", routerA);
  await page.click(".search-settings [data-act=close-menu]");
  await searchInUi(page, 46 + rooms.length);
}

async function checkList(page, phone) {
  for (const [network, station, id] of rooms) {
    const row = page.locator(`.row[data-device="${id}"]`).filter({ hasText: `MS/TP station ${station}` });
    const where = row.locator(".where");
    assert.ok(await where.isVisible(), `station of #${id}`);
    assert.ok((await row.innerText()).includes(`#${id}`));
    assert.equal(await where.innerText(), `${phone ? `Network ${network} · ` : ""}MS/TP station ${station}`);
    if (!phone) {
      assert.ok(await row.locator(".network").isVisible());
      assert.equal(await row.locator(".network").innerText(), String(network));
    }
  }
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
}

async function checkWarning(page, id, first, second) {
  const note = page.locator(".strip.note").filter({ hasText: `Two devices share ID ${id}` });
  await note.waitFor();
  const line = await note.locator(".note-line").innerText();
  assert.ok(line.includes(`reads and writes only the one at ${first}`), line);
  assert.match(line, /Give one of them another ID/);
  const details = note.locator("[data-act=note-details]");
  await details.click();
  const text = await note.locator(".note-technical").innerText();
  assert.ok(text.includes(`${first}, ${second}`), text);
  await details.click();
}

// Both rows still open the first station. Its name and router distinguish the two
// controllers even though their temperatures (derived from the ID) are identical.
async function checkDuplicates(page, phone) {
  await checkWarning(page, 1190, `${routerA} → 11:MS/TP 26`, `${routerC} → 42:MS/TP 20`);
  await checkWarning(page, 4194303, `${routerA} → 11:MS/TP 24`, `${routerA} → 11:MS/TP 25`);
  await page.locator("[data-act=hide-notes]").first().click();
  await checkList(page, phone);
  const rows = page.locator('.row[data-device="1190"]');
  // The name may be followed by a "found" chip.
  assert.equal(await rows.count(), 2);
  assert.match(await rows.first().locator(".name").innerText(), /^Room-11-26/);
  assert.match(await rows.last().locator(".name").innerText(), /^Device 1190/);
  for (const row of [rows.first(), rows.last()]) {
    await row.click();
    await page.click('[data-act=open-device][data-id="1190"]:visible');
    await page.waitForSelector('.row[title="Room temperature"]');
    await page.waitForSelector(".status .dot.busy", { state: "hidden" });
    assert.equal(await page.innerText(".pagehead h1"), "Room-11-26");
    assert.ok((await page.innerText(".pagehead .lead")).includes(routerA));
    if (phone) await page.click(".phone-back[data-act=tree-site]");
    else await showSite(page);
  }

  // The unconfigured ID is the BACnet wildcard. Neither row gives a readable device.
  const wildcard = page.locator('.row[data-device="4194303"]');
  assert.equal(await wildcard.count(), 2);
  for (const row of [wildcard.first(), wildcard.last()]) {
    await row.click();
    await page.click('[data-act=open-device][data-id="4194303"]:visible');
    const error = page.locator(".listwrap .strip.err");
    await error.waitFor();
    assert.match(await error.innerText(), /4194303|object list/i);
    if (phone) await page.click(".areas-button");
    await page.click(".tabs a[data-act=tree-site]");
  }
  if (!phone) await page.click("#status .notes-chip");
}

async function slowRoom(page) {
  await page.click('.node[data-act=tree-device][data-device="1203"]');
  // Stop once the object list is known, so the user can see what was left unread.
  // A polled function instead of a locator: in Firefox the locator missed the state while it was shown.
  const progress = { waitFor: () => page.waitForFunction(() => /Values [0-4] of 5/.test(document.querySelector(".status .state")?.textContent ?? "")) };
  await progress.waitFor();
  await page.click(".status [data-act=stop-running]");
  await page.locator(".strip").filter({ hasText: /Reading was stopped; [1-5] objects were not read/ }).waitFor();
  assert.ok(await page.isHidden(".status [data-act=stop-running]"));
  await page.click("[data-act=reload]");
  await progress.waitFor();
  await page.waitForSelector(".status .dot.busy", { state: "hidden" });
  assert.equal(await page.locator(".row[data-point]").count(), 4);
  assert.equal(await page.locator(".row[data-point] .chip.err, .strip.err").count(), 0);
  assert.ok(await page.getByText(/Reading was stopped/).isHidden());
  // The fifth object is the device itself, shown in the heading.
  assert.equal(await page.innerText(".pagehead h1"), "Room-12-20");
  const values = await page.locator(".row[data-point]").evaluateAll((rows) =>
    Object.fromEntries(rows.map((row) => [row.title, row.querySelector(".value").textContent])));
  assert.deepEqual(values, {
    "Room temperature": "20.3°C", "Room setpoint": "21°C", "Fan command": "inactive", "Operating mode": "Off (1)",
  });
}

async function changeSetpoint(page) {
  await openDevice(page, "Room-11-18");
  const row = page.locator('.row[data-point][title="Room setpoint"]');
  const value = row.locator(".value");
  assert.equal(await value.textContent(), "21°C");
  await row.click();
  await page.click("[data-act=ask-write]");
  assert.ok(await page.isHidden("#new-value"));
  await page.click("text=Allow changes for this session");
  await page.fill("#new-value", "23.5");
  await page.click("button[data-act=write]");
  const release = page.locator(".slot-row.mine [data-act=release][data-priority='8']");
  await release.waitFor();
  assert.equal(await value.textContent(), "23.5°C");
  await release.click();
  await release.waitFor({ state: "hidden" });
  assert.equal(await value.textContent(), "21°C");
  assert.equal(await page.locator(".slot-row").count(), 0);
}

// One site and one search for both widths. Importing this file starts nothing.
export default {
  name: "Simulated site: routed rooms, duplicate IDs, stop and retry on a slow trunk, write and release",
  async run({ page, base }) {
    const exe = process.platform === "win32" ? ".exe" : "";
    const program = fileURLToPath(new URL(`../../target/debug/examples/simulated_site${exe}`, import.meta.url));
    const site = spawn(program, ["127.0.1.1", port], { stdio: ["ignore", "pipe", "inherit"] });
    const closed = new Promise((resolve) => site.once("close", resolve));
    try {
      await waitForSite(site);
      const wide = page.viewportSize();
      await search(page, base);
      await checkDuplicates(page, false);
      await page.setViewportSize({ width: 390, height: 844 });
      await checkDuplicates(page, true);
      await page.setViewportSize(wide);
      await slowRoom(page);
      await showSite(page);
      await changeSetpoint(page);
    } finally {
      site.kill();
      await closed;
    }
  },
};
