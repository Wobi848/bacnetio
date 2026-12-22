import { assert, open, openDevice, searchByApi, searchInUi } from "./helpers.mjs";

// Writing where a technician on site gets into trouble: a double click, a page that is out of date,
// a device that stops answering, a typing slip, a description changed twice in one session.
const VALVE = "devices/1001/objects/1/1";
const SERVER_NO_ANSWER = "no answer: it is not known whether the device took the change";

async function openValveForm(page) {
  await page.click(".row[data-point]:has-text('Heating valve')");
  await page.waitForSelector(".detail .big");
  if (await page.$("button[data-act=ask-write]")) await page.click("button[data-act=ask-write]");
  if (await page.$("button[data-act=unlock]")) await page.click("button[data-act=unlock]");
  await page.waitForSelector("#new-value");
}

/** Counts the requests the page sends to `pattern` (a RegExp on the URL) with POST, from now on. */
function countPosts(page, pattern) {
  const seen = [];
  page.on("request", (request) => {
    if (request.method() === "POST" && pattern.test(request.url())) seen.push(request.postData());
  });
  return seen;
}

/** The page's controls that write: a double click on any of them must write once. */
async function doubleClick(page) {
  const writes = countPosts(page, /\/objects\/1\/1\/(write|release)$/);
  await page.fill("#new-value", "61");
  await page.dblclick("button[data-act=write]");
  await page.waitForSelector(".slot-row.mine");
  assert.equal(writes.length, 1, "one click of two writes once");
  await page.dblclick("button[data-act=release][data-priority='8']");
  await page.waitForFunction(() => !document.querySelector(".slot-row.mine"));
  assert.equal(writes.length, 2, "a double click on Release releases once");
  assert.equal((await (await page.request.get(`${page.url().split("#")[0]}api/log`)).json()).length, 2, "the log holds each write once");
}

/** The slot is another system's by now, the page does not know yet: Release takes nothing away. */
async function staleRelease(page, api, another) {
  await api(`${VALVE}/write`, "POST", { value: "40", priority: 8 });
  await page.waitForSelector(".slot-row.mine");
  const other = await another();
  await searchByApi(other.api);
  await other.api(`${VALVE}/write`, "POST", { value: "60", priority: 8 });
  // bacnetio counts a slot as taken over once the device has shown another value for 10 s
  for (let attempt = 0; attempt < 200; attempt++) {
    if ((await api(VALVE)).priority_array.find((slot) => slot.priority === 8).mine === false) break;
    await new Promise((done) => setTimeout(done, 100));
  }
  // the page keeps what it showed: no polling until the click
  await page.route("**/api/devices/1001/objects/1/1**", (route) => (route.request().method() === "GET" ? route.abort() : route.continue()));
  assert.equal(await page.locator(".slot-row.mine").count(), 1, "the page still shows the slot as its own");
  await page.click("button[data-act=release][data-priority='8']");
  await page.waitForFunction(() => /holds 60.*another system wrote over it/.test(document.querySelector(".detail").textContent));
  assert.equal((await api(VALVE)).priority_array.find((slot) => slot.priority === 8).value, "60 %", "the other system's value is still there");
  await page.unroute("**/api/devices/1001/objects/1/1**");
  // the page reads the slot again and no longer offers its release as the page's own
  await page.waitForFunction(() => !document.querySelector(".slot-row.mine"));
  await other.api(`${VALVE}/release`, "POST", { priority: 8 });
  await api("log").then((entries) => assert.equal(entries.filter((entry) => entry.action === "release" && !entry.error).length, 1, "only the release of the first part"));
}

/** What a person reads and keeps when the write fails. */
async function failedWrite(page) {
  await page.route("**/objects/1/1/write", (route) => route.fulfill({ status: 502, json: { error: SERVER_NO_ANSWER } }));
  await page.fill("#new-value", "55");
  await page.click("button[data-act=write]");
  await page.waitForFunction(() => /It is not known whether the device took the change/i.test(document.querySelector(".detail .strip.err")?.textContent ?? ""));
  assert.equal(await page.inputValue("#new-value"), "55", "what was typed stays after a failed write");
  await page.unroute("**/objects/1/1/write");
  // a typing slip quotes the text: a very long one stays inside the details
  await page.fill("#new-value", `${"7".repeat(40)}..${"x".repeat(2000)}`);
  await page.click("button[data-act=write]");
  await page.waitForFunction(() => /is not a number/.test(document.querySelector(".detail .strip.err")?.textContent ?? ""));
  assert.ok(await page.locator(".detail .strip.err").evaluate((strip) => strip.closest(".detail").scrollWidth <= strip.closest(".detail").clientWidth), "a long refusal does not widen the details");
}

async function chooseNine(page) {
  await page.click("[data-act=view-menu]");
  await page.click("[data-act=select-toggle]");
  await page.fill("#filter", "Room temp 2.0");
  await page.waitForFunction(() => document.querySelectorAll(".row[data-point]").length === 9);
  await page.click("[data-act=pick-shown]");
}

async function openMany(page, kind, value) {
  await page.click("[data-act=many-open]");
  await page.waitForSelector(".many-panel");
  await page.selectOption("#many-kind", kind);
  if (kind === "outOfService") await page.selectOption("#many-value", value);
  else await page.fill("#many-value", value);
  if (await page.$(".many-panel [data-act=unlock]")) await page.click(".many-panel [data-act=unlock]");
}

async function writeMany(page) {
  await page.click("[data-act=many-ask]");
  await page.waitForSelector(".many-panel .ask [data-act=many-write]");
  await page.click("[data-act=many-write]");
  await page.waitForSelector(".many-panel [data-act=many-close]", { timeout: 30000 });
}

/** The device stops answering in the middle: the rest is not tried one by one, the person is told. */
async function deviceDropsOut(page, api) {
  await openMany(page, "outOfService", "true");
  const writes = countPosts(page, /\/objects\/0\/\d+\/property$/);
  let sent = 0;
  await page.route("**/objects/0/*/property", (route) => {
    sent++;
    return sent < 3 ? route.continue() : route.fulfill({ status: 502, json: { error: SERVER_NO_ANSWER } });
  });
  await writeMany(page);
  assert.equal(writes.length, 3, "after the first silence the others are not tried");
  const panel = await page.textContent(".many-panel");
  assert.match(panel, /2 written, 1 not written, 6 not tried/);
  assert.match(panel, /It is not known whether the device took the change/i);
  assert.equal((await api("held")).filter((entry) => entry.type === 0).length, 2, "only what was acknowledged is held");
  await page.unroute("**/objects/0/*/property");
  await page.click("[data-act=many-close]");
  await openMany(page, "outOfService", "false");
  await writeMany(page);
  // only the two that took it are set back; the others are not out of service
  assert.match(await page.textContent(".many-panel"), /2 written, 0 not written/);
  await page.click("[data-act=many-close]");
}

/** What the list says a description is must be what was written, or a change back is left out as "already so". */
async function descriptionTwice(page) {
  await openMany(page, "description", "Küche – Zähler ✓ 日本語 😀");
  await writeMany(page);
  await page.click("[data-act=many-close]");
  await openMany(page, "description", "");
  assert.match(await page.textContent(".many-table tbody tr"), /Küche – Zähler ✓ 日本語 😀/, "the table shows the description now");
  assert.equal(await page.isDisabled("[data-act=many-ask]"), false, "clearing it is not left out as already so");
  await writeMany(page);
  assert.match(await page.textContent(".many-panel"), /9 written, 0 not written/);
  await page.click("[data-act=many-close]");
}

export default {
  name: "Writing under strain: double click, out-of-date page, silent device, typing slips",
  async run({ page, base, api, another }) {
    await open(page, base);
    await searchInUi(page);
    await openDevice(page, "AHU-01");
    await openValveForm(page);
    await doubleClick(page);
    await staleRelease(page, api, another);
    await failedWrite(page);
    await chooseNine(page);
    await deviceDropsOut(page, api);
    await descriptionTwice(page);
  },
};
