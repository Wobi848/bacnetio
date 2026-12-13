import { assert, open, openDevice, readListsInSearch, searchInUi } from "./helpers.mjs";

const focused = (page) => page.evaluate(() => document.activeElement.id || document.activeElement.tagName);
const rows = (page) => page.$$eval(".tree [role=treeitem]", (nodes) => nodes.map((node) => node.id));
const expanded = (page, id) => page.getAttribute(`[id="${id}"]`, "aria-expanded");

/** Presses Tab until the focused element matches `selector`. */
async function tabTo(page, selector, key = "Tab") {
  for (let presses = 0; presses < 150; presses++) {
    await page.keyboard.press(key);
    if (await page.evaluate((wanted) => document.activeElement.matches(wanted), selector)) return;
  }
  throw new Error(`${selector} is not reached with ${key}`);
}

// The navigation tree and the priority slots take the focus and keys (concept-keyboard.md step 1);
// the mouse leaves no focus on them, and locked slots are no focus stops.
export default {
  name: "Keyboard: navigation tree and priority array",
  async run({ page, base, api }) {
    await open(page, base);
    // with the object lists, the closed devices can open before they are read
    await readListsInSearch(page);
    await searchInUi(page);
    assert.equal(await page.locator(".tree [role=treeitem][tabindex='0']").count(), 1);
    // Tab from the entry above the tree enters it
    await page.focus(".tabs a[data-act=tree-site]");
    await page.keyboard.press("Tab");
    const [first, second] = await rows(page);
    assert.equal(await focused(page), first);
    await page.keyboard.press("ArrowDown");
    assert.equal(await focused(page), second);
    await page.keyboard.press("Home");
    assert.equal(await focused(page), first);
    await page.keyboard.press("End");
    assert.equal(await focused(page), second);
    await page.keyboard.press("ArrowUp");

    // Right opens, then goes in; Left goes to the parent, then closes
    assert.equal(await expanded(page, first), "false");
    await page.keyboard.press("ArrowRight");
    assert.equal(await expanded(page, first), "true");
    assert.equal(await focused(page), first);
    await page.keyboard.press("ArrowRight");
    const child = await focused(page);
    assert.ok(child.startsWith(`${first}:`), child);
    await page.keyboard.press("ArrowLeft");
    assert.equal(await focused(page), first);
    await page.keyboard.press("ArrowLeft");
    assert.equal(await expanded(page, first), "false");

    // the keys of the list and the areas rest in the tree
    for (const key of ["4", "t", "f", "/", "PageDown"]) await page.keyboard.press(key);
    assert.equal(await focused(page), first);
    assert.equal(await page.evaluate(() => location.hash), "#/workspace");
    assert.ok(await page.locator("#activity").isHidden());
    assert.equal(await page.locator(".row[data-device].active").count(), 0);

    // Enter opens the device in the list, and the focus stays on its row
    await page.keyboard.press("Enter");
    await page.waitForSelector(".row[data-point], .row.group", { timeout: 30000 });
    await page.waitForFunction(() => !document.querySelector(".status .dot.busy"), null, { timeout: 30000 });
    assert.equal(await focused(page), first);
    assert.equal(await page.getAttribute(`[id="${first}"]`, "aria-selected"), "true");
    // the tree is left with one Tab and entered again at the same row
    await page.keyboard.press("Tab");
    assert.equal(await page.evaluate(() => Boolean(document.activeElement.closest(".tree"))), false);
    await page.keyboard.press("Shift+Tab");
    assert.equal(await focused(page), first);

    // Enter on a type of a device not open: its row goes, the focus stays on the device
    const other = (await rows(page)).filter((id) => /^tree:\d+$/.test(id)).find((id) => id !== first);
    await page.focus(`[id="${other}"]`);
    await page.keyboard.press("ArrowRight");
    await walkToType(page, other);
    await page.keyboard.press("Enter");
    await page.waitForFunction((id) => document.querySelector(`[id="${id}"]`)?.getAttribute("aria-selected") === "true", other, { timeout: 30000 });
    await page.waitForFunction(() => !document.querySelector(".status .dot.busy"), null, { timeout: 30000 });
    assert.equal(await focused(page), other);

    // a click leaves no focus behind: the arrows move through the list as before
    await openDevice(page, "AHU-01");
    // Enter on a type may have left the list narrowed
    if (await page.$("[data-act=filters-clear]")) await page.click("[data-act=filters-clear]");
    assert.equal(await focused(page), "BODY");

    // locked, the slots are no focus stops
    await page.click(".row[data-point]:has-text('Heating valve')");
    await page.click("button[data-act=priority-grid]");
    assert.equal(await page.locator(".slots [tabindex], .slots button").count(), 0);
    await page.click("button[data-act=ask-write]");
    await page.click("text=Allow changes for this session");
    const before = (await api("log")).length;
    await page.focus("button[data-act=priority-grid]");
    await tabTo(page, ".slot[role=button]");
    assert.equal(await focused(page), "slot-1");
    assert.equal(await page.getAttribute("#slot-1", "aria-label"), "Priority 1, empty, Manual life safety");
    for (let step = 0; step < 4; step++) await page.keyboard.press("Tab");
    await page.keyboard.press("Enter");
    assert.equal(await page.inputValue("#priority"), "5");
    assert.equal(await focused(page), "slot-5", "the focus survives the redraw");
    await page.keyboard.press("Tab");
    await page.keyboard.press(" ");
    assert.equal(await page.inputValue("#priority"), "6");
    assert.equal(await page.getAttribute("#slot-6", "aria-pressed"), "true");
    assert.equal((await api("log")).length, before, "choosing writes nothing");
    await page.click("#slot-7");
    assert.equal(await focused(page), "BODY");
    assert.equal(await page.inputValue("#priority"), "7");
  },
};

/** Walks down from a device's row to the first of its object types. */
async function walkToType(page, device) {
  const type = `[id^="${device}:type:"]`;
  await page.waitForSelector(type);
  for (let presses = 0; presses < 40; presses++) {
    await page.keyboard.press("ArrowDown");
    if (await page.evaluate((wanted) => document.activeElement.matches(wanted), type)) return;
  }
  throw new Error("no object type in the tree");
}
